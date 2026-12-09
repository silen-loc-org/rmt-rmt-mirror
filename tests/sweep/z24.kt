// when as an expression over a sealed hierarchy with an object branch and smart casts; when over Any with is-branches
// returning primitives converted to text; when without subject with a Char? smart cast.
sealed class Expr
class Num(val v: Long) : Expr()
class Add(val l: Expr, val r: Expr) : Expr()
class Neg(val e: Expr) : Expr()
object Zero : Expr()

fun eval(e: Expr): Long = when (e) {
    is Num -> e.v
    is Add -> eval(e.l) + eval(e.r)
    is Neg -> -eval(e.e)
    Zero -> 0L
}

fun describe(x: Any): String = when (x) {
    is Int -> if (x > 10) "big int ${x + 1}" else "small int $x"
    is Long -> "long ${x shl 2}"
    is Double -> "double ${x * 2}"
    is String -> "str ${x.length}"
    is IntArray -> "ints ${x.size}"
    else -> "other"
}

fun classify(c: Char?): Int = when {
    c == null -> -1
    c.isDigit() -> c - '0'
    c in 'a'..'f' -> 10 + (c - 'a')
    else -> 99
}

fun main() {
    println(eval(Add(Num(4), Neg(Add(Num(1), Zero)))))
    for (x in listOf<Any>(3, 30, 5L, 2.5, "hey", intArrayOf(1, 2), 'c')) println(describe(x))
    println(classify('7'))
    println(classify('c'))
    println(classify('z'))
    println(classify(null))
    val v: Any = 12
    val w = when (v) {
        is Int -> v * 2
        else -> 0
    }
    println(w)
    val neg = Neg(Num(5))
    println(if (neg is Neg) eval(neg.e) * 3 else -1L)
}
