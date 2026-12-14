// Shapes of rows 15r44f2c (copyOf of a primitive array parameter), 15u39c8 (a nullable Result from a call)
// and 15s4i17 (a Java call's platform value given to an erased type parameter).
class Stats(samples: DoubleArray) {
    private val sorted: DoubleArray = samples.copyOf().also { it.sort() }
    fun first(): Double = sorted[0]
}

fun copyFirst(s: DoubleArray): DoubleArray = s.copyOf()

fun pick(r: Result<Int>): Result<Int>? = if (r.isSuccess) r else null

fun main() {
    println(Stats(doubleArrayOf(3.0, 1.0)).first())
    println(copyFirst(doubleArrayOf(2.0, 5.0)).toList())
    println(pick(Result.success(5)))
    println(pick(Result.failure(RuntimeException("x"))))
    val m = java.util.TreeMap<Int, String>()
    m[1] = "a"
    m[3] = "b"
    println(m.firstKey() to m.lastKey())
}
