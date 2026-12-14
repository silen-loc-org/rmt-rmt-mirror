// An elvis of a nullable value class over a reference (`Sku?` is its `String`) typed as another reference type: the
// non-null value is boxed by `box-impl` before the join, the right value is the null path (row 15u40f2). A nullable
// value class over a primitive (`Pct?`) with a primitive right value typed `Any` boxes the right value.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Pct(val value: Int)

fun pick(b: Boolean): Sku? = if (b) Sku("m") else null

fun describe(a: Any): String = "d:$a"

fun main() {
    val n = listOf(1, 2, 3).size
    val s: Sku? = if (n == 3) Sku("s") else null
    val e: Sku? = if (n == 2) Sku("e") else null
    val a: Any = s ?: "n"
    val b: Any = e ?: "none"
    println(a)
    println(b)
    println(describe(s ?: 7))
    println(describe(e ?: "x"))
    println("tpl ${s ?: "z"} ${e ?: "w"}")
    val y: Any? = pick(false) ?: "k"
    println(y)
    println(pick(true) ?: "q")
    val p: Pct? = if (n == 3) Pct(9) else null
    val q: Any = p ?: 4
    println(q)
    println(describe(p ?: 5))
    println("pct ${p ?: 6}")
    val t: Any = (s ?: "w").toString()
    println(t)
}
