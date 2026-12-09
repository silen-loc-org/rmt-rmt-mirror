fun cmpDouble(): Int = 5.0.compareTo(3.0)

fun cmpFloat(): Int = 1.5f.compareTo(2.5f)

fun cmpLong(): Int = 3L.compareTo(2L)

fun cmpInt(): Int = 3.compareTo(2)

fun cmpNegZero(): Int = 0.0.compareTo(-0.0)

fun cmpNaN(): Int = Double.NaN.compareTo(1.0)

fun cmpMixed(): Int = 2L.compareTo(1.5f)

fun cmpIntFloat(): Int = 16777217.compareTo(16777216.0f)

fun cmpBranch(): String = if (1.5.compareTo(2.0) < 0) "less" else "not less"

fun main() {
    println(cmpDouble())
    println(cmpFloat())
    println(cmpLong())
    println(cmpInt())
    println(cmpNegZero())
    println(cmpNaN())
    println(cmpMixed())
    println(cmpIntFloat())
    println(cmpBranch())
    println(5.0.compareTo(3.0))
    println(Double.NaN.compareTo(Double.NaN))
}
