// `?.` on a primitive with an elvis, run on the null and the non-null path (row 15r35aq15h).
fun param(k: Int?): Int = k?.plus(1) ?: 0

fun afterBang(p: Int?) {
    println(p!! + 1)
    println(p?.plus(1) ?: 0)
}

fun main() {
    println(param(null))
    println(param(42))
    val z: Int? = null
    println(z?.times(2) ?: 0)
    val d: Int? = 42
    println(d?.times(2) ?: -1)
    afterBang(7)
    val k: Int? = 42
    println(k!! + 1)
    println(k?.plus(1) ?: 0)
    println(k?.toLong() ?: 0L)
}
