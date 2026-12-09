// Sweep of row 15u35m2d: the setter of a `var` of an `Array` type (instance, object, top level, companion)
// checks its value with `checkNotNullParameter`; a null argument fails the same way as kotlinc's.
class Holder {
    var names: Array<String> = arrayOf("a")
    var inner: Array<Int> = arrayOf(1)
}

object Obj {
    var items: Array<String> = arrayOf("x")
}

class Companion2 {
    companion object {
        var tags: Array<String> = arrayOf("c")
    }
}

var top: Array<String> = arrayOf("t")

fun main() {
    val h = Holder()
    h.names = arrayOf("b")
    h.inner = arrayOf(2, 3)
    Obj.items = arrayOf("y")
    Companion2.tags = arrayOf("d")
    top = arrayOf("z")
    println(h.names[0] + h.inner.size + Obj.items[0] + Companion2.tags[0] + top[0])
}
