interface Shape { val area: Double; val name: String get() = "shape" }
class Rect(val w: Double, val h: Double) : Shape { override val area get() = w * h; override val name = "rect" }
fun main() { val s: Shape = Rect(2.0, 3.0); println("${s.name} ${s.area}") }
