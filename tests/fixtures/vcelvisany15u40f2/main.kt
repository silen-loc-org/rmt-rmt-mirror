@JvmInline
value class Sku(val code: String)

@JvmInline
value class Pct(val value: Int)

fun pick(b: Boolean): Sku? = if (b) Sku("m") else null

fun main() {
    val z = listOf(1, 2).size - 2
    val s: Sku? = if (z == 0) null else Sku("s")
    val a: Any = s ?: "n"
    println(a)
    println(s ?: "n")
    val x: Any = pick(false) ?: "none"
    println(x)
    val p: Pct? = if (z == 0) null else Pct(9)
    val b: Any = p ?: 4
    println(b)
    println("t ${s ?: "n"} ${p ?: 3}")
    val y: Any? = s ?: "k"
    println(y)
    val st: String = (s ?: "w").toString()
    println(st)
    val t: Sku? = if (z == 1) null else Sku("t")
    val c: Any = t ?: "c"
    println(c)
    println(pick(true) ?: "q")
    println("u ${pick(true) ?: "r"} ${t ?: "v"}")
}
