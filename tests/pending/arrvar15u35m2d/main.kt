// A `var` of an `Array` type: kotlinc's setter checks its `<set-?>` parameter (`checkNotNullParameter`), rmt
// writes the setter without the check (row 15u35m2d).
class Holder {
    var names: Array<String> = arrayOf("a")
}

fun main() {
    val h = Holder()
    h.names = arrayOf("b")
    println(h.names[0])
}
