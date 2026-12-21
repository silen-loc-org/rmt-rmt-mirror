// `?.` on a primitive with an elvis: a local, a parameter, a property, a constant null, and a receiver that is
// smart-cast to a non-null Int after `!!` (the elvis is dropped: the value is never null).
val kp: Int? = 5

fun param(k: Int?): Int = k?.plus(1) ?: 0

fun nonNullParam(n: Int): Int = n?.plus(1) ?: 0

fun afterBang(p: Int?) {
    println(p!! + 1)
    println(p?.plus(1) ?: 0)
}

fun main() {
    val a: Int? = 42
    println(a?.plus(1) ?: 0)
    val d: Int? = 42
    val r = d?.times(2) ?: -1
    println(r)
    println(kp?.plus(1) ?: 0)
    println(param(42))
    println(nonNullParam(4))
    val s: String? = "hello"
    println(s?.length ?: 0)
    val f: Int? = 42
    println(f?.toLong() ?: 0L)
    val z: Int? = null
    println(z?.times(2) ?: 0)
    afterBang(7)
    val k: Int? = 42
    println(k!! + 1)
    println(k?.plus(1) ?: 0)
    println(k?.toLong() ?: 0L)
    println((k?.inc() ?: 0) + 1)
    val q = k?.times(2) ?: -1
    println(q)
}
