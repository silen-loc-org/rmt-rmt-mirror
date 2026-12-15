// Row 15u35g2bdb: a function-type class bridge for a nullable value class over a reference (`Email?` over `String`)
// as parameter and result: function references and capturing lambdas, null passed through the bridge.
@JvmInline
value class Email(val raw: String)

@JvmInline
value class Count(val n: Int)

fun show(e: Email?): String = if (e != null) e.raw else "none"

fun wrap(e: Email?): Email? = e

fun bump(c: Count?): Int = c?.n ?: -1

fun main() {
    val f: (Email?) -> String = ::show
    println(f(Email("a")))
    println(f(null))
    val g: (Email?) -> Email? = ::wrap
    println(g(Email("b"))?.raw)
    println(g(null)?.raw)
    val k: (Count?) -> Int = ::bump
    println(k(Count(5)))
    println(k(null))
    val m: (Count?) -> Int = { (it?.n ?: 0) + 1 }
    println(m(Count(7)))
    println(m(null))
}
