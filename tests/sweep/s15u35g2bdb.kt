// Row 15u35g2bdb: a function-type class bridge for a nullable value class over a reference (`Email?` over `String`)
// as parameter and result: function references and capturing lambdas, null passed through the bridge.
@JvmInline
value class Email(val raw: String)

@JvmInline
value class Count(val n: Int)

fun show(e: Email?): String = e?.raw ?: "none"

fun wrap(e: Email?): Email? = e

fun bump(c: Count?): Int = c?.n ?: -1

@JvmInline
value class Id(val v: Long)

fun idOf(i: Id?): Long = i?.v ?: -1L

fun keep(i: Id?): Id? = i

fun main() {
    val q: (Id?) -> Long = ::idOf
    println(q(Id(9L)))
    println(q(null))
    val r: (Id?) -> Id? = ::keep
    println(r(Id(10L))?.v)
    println(r(null)?.v)
    val f: (Email?) -> String = ::show
    println(f(Email("a")))
    println(f(null))
    val g: (Email?) -> Email? = ::wrap
    println(g(Email("b"))?.raw)
    println(g(null)?.raw)
    val prefix = "p:"
    val h: (Email?) -> String = { prefix + (it?.raw ?: "none") }
    println(h(Email("c")))
    println(h(null))
    val k: (Count?) -> Int = ::bump
    println(k(Count(5)))
    println(k(null))
    val m: (Count?) -> Int = { (it?.n ?: 0) + 1 }
    println(m(Count(7)))
    println(m(null))
}
