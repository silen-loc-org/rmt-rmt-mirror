open class Holder {
    private val List<Int>.secret: Int get() = size + 1
    open val List<Int>.total: Int get() = size + 1
    var List<Int>.tail: Int
        get() = size + 2
        set(value) {
            println("set $value")
        }
    private var String.note: String
        get() = this + "?"
        set(value) {
            println("note $value")
        }

    fun sum(xs: List<Int>): Int = xs.secret + xs.total
    fun bump(xs: List<Int>, words: String) {
        xs.tail = 3
        words.note = "x"
    }
    fun peek(words: String): String = words.note
}

class Sub : Holder() {
    override val List<Int>.total: Int get() = size + 10
}

fun main() {
    val h = Holder()
    val s = Sub()
    val xs = listOf(5, 6, 7, 8)
    println(h.sum(xs))
    println(s.sum(xs))
    h.bump(xs, "w")
    println(h.peek("p"))
    println(with(s) { xs.total })
    println(with(h) { xs.tail })
}
