object O {
    @JvmField val x = "a"
    @JvmField var n = 1
    fun bump() { n = n + 1 }
    fun show() = x
}

fun main() {
    println(O.x)
    println(O.show())
    O.n = 2
    O.bump()
    println(O.n)
    O.n++
    println(++O.n)
    O.n += 2
    println(O.n)
}
