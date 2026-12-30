//! Operaciones de scroll: `EnsureVisible` desliza el scrollable hasta
//! hacer visible el item seleccionado (estilo fzf/rofi).

use iced::advanced::widget::operation::scrollable::scroll_to as core_scroll_to;
use iced::advanced::widget::operation::{Outcome, Scrollable as ScrollableState};
use iced::advanced::widget::Operation;
use iced::widget::{scrollable, Id};
use iced::{Rectangle, Vector};

use crate::message::Message;

/// [`Operation`] que mide la posición del item seleccionado dentro del
/// scrollable y, si quedó fuera del área visible, encadena un `scroll_to`
/// para traerlo a la vista.
pub(crate) struct EnsureVisible {
    item: Id,
    list: Id,
    item_bounds: Option<Rectangle>,
    list_bounds: Option<Rectangle>,
    scroll_y: f32,
}

impl EnsureVisible {
    pub(crate) fn new(item: Id, list: Id) -> Self {
        Self {
            item,
            list,
            item_bounds: None,
            list_bounds: None,
            scroll_y: 0.0,
        }
    }
}

impl Operation<Message> for EnsureVisible {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Message>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.item) {
            self.item_bounds = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn ScrollableState,
    ) {
        if id == Some(&self.list) {
            self.list_bounds = Some(bounds);
            // `translation.y` es el offset de scroll actual (positivo = bajado).
            self.scroll_y = translation.y;
        }
    }

    fn finish(&self) -> Outcome<Message> {
        let (Some(item), Some(list)) = (self.item_bounds, self.list_bounds) else {
            return Outcome::None;
        };
        // Coordenadas de contenido (sin desplazar): el tope del item respecto
        // al tope del área visible del scrollable.
        let item_top = item.y - list.y;
        let item_bottom = item_top + item.height;
        let view_bottom = self.scroll_y + list.height;

        let target = if item_top < self.scroll_y {
            // Por encima del área visible: alinearlo arriba.
            item_top
        } else if item_bottom > view_bottom {
            // Por debajo: alinearlo abajo.
            item_bottom - list.height
        } else {
            return Outcome::None;
        };

        let op: Box<dyn Operation<Message>> = Box::new(core_scroll_to(
            self.list.clone(),
            scrollable::AbsoluteOffset {
                x: None,
                y: Some(target.max(0.0)),
            },
        ));
        Outcome::Chain(op)
    }
}

/// Task que devuelve el scrollable al tope. Se usa al abrir el popup:
/// `selected`/`query` se resetean en `show_popup` pero el offset del
/// scrollable sobrevive entre aperturas (la ventana se oculta, no se
/// destruye) y la lista reaparecía "abajo".
pub(crate) fn scroll_to_top(list: Id) -> iced::Task<Message> {
    iced::advanced::widget::operate(core_scroll_to(
        list,
        scrollable::AbsoluteOffset {
            x: None,
            y: Some(0.0),
        },
    ))
}
