interface Sized {
    val length: Long?
    val count: Int?
}

class S(override val length: Long?, override val count: Int?) : Sized

fun countFive(s: Sized): Boolean = s.count == 5

fun empty(s: Sized): Boolean = s.length != null && s.length == 0L

fun zero(s: Sized): Boolean = s.count == 0

fun notFive(s: Sized): Boolean = s.length != 5L

fun local(n: Long?): String = if (n == 3L) "three" else "other"

fun main() {
    val s = S(0L, null)
    println(empty(s))
    println(zero(s))
    println(notFive(s))
    println(local(3L))
}
