const val LIMIT = Short.MAX_VALUE

fun template(): String = "${Char.MAX_VALUE.code} ${Float.MAX_VALUE} ${Long.SIZE_BYTES}"

fun code(): String = "${Char.MAX_VALUE.code}"

fun limit(): String = "limit=$LIMIT"

fun pinf(): Boolean = Float.POSITIVE_INFINITY > Float.MAX_VALUE

fun ninf(): Boolean = Double.NEGATIVE_INFINITY < Double.MIN_VALUE

fun main() {
    println(template())
    println(code())
    println(limit())
    println(LIMIT)
    println(pinf())
    println(ninf())
    println(Byte.MIN_VALUE)
}
