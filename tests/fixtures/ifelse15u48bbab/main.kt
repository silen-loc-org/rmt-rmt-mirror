class Box(val n: Int) {
    fun show(s: String) { println("$s $n") }
}

inline fun Box.ifElse(flag: Boolean, block: (Box) -> Unit): Box {
    if (flag) block(this) else block(this)
    return this
}

inline fun Box.whenNoElse(k: Int, block: (Box) -> Unit): Box {
    when (k) {
        1 -> block(this)
    }
    return this
}

inline fun Box.whenElse(k: Int, block: (Box) -> Unit): Box {
    when (k) {
        1 -> block(this)
        else -> block(this)
    }
    return this
}

inline fun Int.ifPos(block: (Int) -> Unit): Int {
    if (this > 0) block(this) else block(this + 1)
    return this
}

inline fun Box.ifNoElse(flag: Boolean, block: (Box) -> Unit): Box {
    if (flag) block(this)
    return this
}

fun a(b: Box, c: Boolean) {
    b.ifElse(c) { it.show("a") }
}

fun b(b: Box, k: Int) {
    b.whenNoElse(k) { it.show("b") }
}

fun c(b: Box, k: Int) {
    b.whenElse(k) { it.show("c") }
}

fun d(x: Int) {
    x.ifPos { println(it) }
}

fun e(b: Box, c: Boolean) {
    b.ifNoElse(c) { it.show("e") }
}

fun main() {
    val b = Box(3)
    a(b, true)
    b(b, 1)
    c(b, 2)
    d(4)
    e(b, false)
    println("done")
}
