// Inline `let` and `also` on platform `Int!` and `Long!` receivers (`Integer.valueOf`, `java.lang.Long.valueOf`):
// the wrapper is kept in the lambda's parameter and read with `intValue`/`longValue` at each use.
fun ai(n: Int) = Integer.valueOf(n)
fun al(n: Int) = java.lang.Long.valueOf(n.toLong())

fun letReturn(n: Int): Int = ai(n).let { it + 1 }

fun letVal(n: Int): Int {
    val x = ai(n).let { it * 3 }
    return x - 2
}

fun letLong(n: Int): Long = al(n).let { it + 10L }

fun letString(n: Int): String = ai(n).let { "v$it" }

fun letPlusTwo(n: Int): Int = ai(n).let { it + 1 } + 2

fun alsoStatement(n: Int): Int {
    ai(n).also { }
    return n
}

fun alsoLong(n: Int): Long {
    al(n).also { }
    return 7L
}

fun main() {
    println(letReturn(4))
    println(letVal(4))
    println(letLong(4))
    println(letString(4))
    println(letPlusTwo(4))
    println(alsoStatement(4))
    println(alsoLong(4))
}
