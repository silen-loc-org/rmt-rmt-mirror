class Box(val v: Int) {
    fun show(s: String) {
        println(s + v)
    }
}

inline fun Box.tap(b: (Box) -> Unit): Box {
    b(this)
    return this
}

fun a(x: Box): Int {
    val r = x.tap { it.show("a") }
    return r.v
}

fun main() {
    val bx = Box(3)
    println(a(bx))
    bx.tap { it.show("m") }.show("end")
}
