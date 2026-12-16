// User inline functions that return their receiver, called as statements with discarded results.
class Box(val label: String) {
    var hits = 0
    fun show(s: String) {
        hits++
        println("$label:$s")
    }
}

inline fun Box.tap(block: (Box) -> Unit): Box {
    block(this)
    return this
}

inline fun <T> T.mark(block: (T) -> Unit): T {
    block(this)
    return this
}

fun run1(x: Box) {
    x.tap { it.show("a") }
    x.tap { it.show("b") }
}

fun run2(x: Box, n: Int): Int {
    x.tap { it.show("c$n") }
    val kept = x.tap { it.show("d") }
    return kept.hits + n
}

fun run3(s: String) {
    s.length.toString().mark { println(it) }
    "text".mark { println("$it!") }
}

fun main() {
    val b = Box("q")
    run1(b)
    println(run2(b, 3))
    run3("z")
    println(b.hits)
}
