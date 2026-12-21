// Member extension properties of a class: a private read-only one, an open read-only one with an override in a
// subclass, and a `var` with a setter, stored from a member function. The reads are on the holder through `with`.
open class Holder {
    private val List<Int>.secret: Int get() = size + 1
    open val List<Int>.total: Int get() = size + 1
    var List<Int>.tail: Int
        get() = size + 2
        set(value) {
            println(value)
        }

    fun sum(xs: List<Int>): Int = xs.secret + xs.total

    fun bump(xs: List<Int>) {
        xs.tail = 3
    }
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
    h.bump(xs)
    println(with(s) { xs.total })
    println(with(h) { xs.tail })
}
