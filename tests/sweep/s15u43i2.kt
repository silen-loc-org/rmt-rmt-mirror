// `val v: Any = <Int literal>` read by an `is Int` check that folds (the box is removed when every use unboxes);
// variants: the check's branch result, an escaping `println(v)`, a `String` branch, a second boxed local.
fun pick(n: Int): Int {
    val v: Any = n
    return when (v) {
        is Int -> v * 2
        else -> 0
    }
}

fun main() {
    val v: Any = 12
    val w = when (v) {
        is Int -> v * 2
        else -> 0
    }
    println(w)
    val e: Any = 7
    println(e)
    val f = when (e) {
        is Int -> e + 3
        else -> -1
    }
    println(f)
    val s: Any = 5
    val t = when (s) {
        is String -> 1
        else -> 0
    }
    println(t)
    println(pick(21))
}
