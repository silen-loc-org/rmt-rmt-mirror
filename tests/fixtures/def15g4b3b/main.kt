interface Msg {
    fun body(size: Int = 7): Int
    fun size(): Int
}

class Impl : Msg {
    override fun body(size: Int): Int = size + 1
    override fun size(): Int = 5
}

fun use(m: Msg): Int = m.body() + m.body(2)

fun main() {
    println(use(Impl()))
}
