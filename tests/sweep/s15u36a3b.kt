// Row 15u36a3b: a postfix element increment of a `LongArray` or `DoubleArray` as the tail of a `Unit` inlined lambda
// (`also { it[0]++ }`), with an index, a decrement, and as an `if` branch; kotlinc writes no load after the store.
class Acc(val longs: LongArray, val doubles: DoubleArray) {
    fun tick(c: Boolean) {
        if (c) run { longs[0]++ }
    }
}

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

fun longAlsoIndex(arr: LongArray, i: Int) {
    arr.also { it[i + 1]++ }
}

fun doubleAlsoDec(arr: DoubleArray) {
    arr.also { it[0]-- }
}

fun main() {
    val longs = LongArray(2)
    longAlso(longs)
    longAlso(longs)
    longAlsoDec(longs)
    longAlsoIndex(longs, 0)
    val doubles = DoubleArray(1)
    doubleAlso(doubles)
    doubleAlsoDec(doubles)
    val ints = IntArray(1)
    intAlso(ints)
    val acc = Acc(LongArray(1), DoubleArray(1))
    acc.tick(true)
    acc.tick(false)
    println(longs[0].toString() + longs[1] + doubles[0] + ints[0] + acc.longs[0])
}
