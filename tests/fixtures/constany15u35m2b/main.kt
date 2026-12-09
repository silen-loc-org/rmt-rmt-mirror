// A property of a supertype (`Any`, `CharSequence`) with a literal initializer has no `HAS_CONSTANT` flag in
// kotlinc's metadata (row 15u35m2b); a `String` property with one does.
class Shapes {
    val any: Any = "x"
    val cs: CharSequence = "s"
    val text: String = "t"
}

fun main() {
    val s = Shapes()
    println(s.any.toString() + s.cs + s.text)
}
