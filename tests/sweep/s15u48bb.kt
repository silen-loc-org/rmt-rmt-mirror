class Box(val v: Int) {
    fun show(s: String) {
        println(s + v)
    }
}

inline fun Box.tap(b: (Box) -> Unit): Box {
    b(this)
    return this
}

fun top(b: Box) {
    println("top " + b.v)
}

fun a(x: Box): Int {
    val r = x.tap { it.show("a") }
    return r.v
}

fun c(x: Box): Int {
    val r = x.tap { top(it) }
    return r.v + 1
}

fun main() {
    println(a(Box(3)))
    println(c(Box(4)))
    Box(5).tap { it.show("m") }.show("end")
}
