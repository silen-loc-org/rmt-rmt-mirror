fun longAlso(arr: LongArray) {
    arr.also { it[0]++ }
}

fun doubleAlso(arr: DoubleArray) {
    arr.also { it[0]++ }
}

fun intAlso(arr: IntArray) {
    arr.also { it[0]++ }
}

fun longAlsoDec(arr: LongArray) {
    arr.also { it[0]-- }
}

fun longAlsoPre(arr: LongArray) {
    arr.also { ++it[0] }
}

fun longAlsoIndex(arr: LongArray, i: Int) {
    arr.also { it[i + 1]++ }
}

fun main() {
    val longs = LongArray(2)
    longAlso(longs)
    longAlsoDec(longs)
    longAlsoPre(longs)
    longAlsoIndex(longs, 0)
    val doubles = DoubleArray(1)
    doubleAlso(doubles)
    val ints = IntArray(1)
    intAlso(ints)
    println(longs[0].toString() + doubles[0] + ints[0])
}
