// A reversed progression whose reversed last is Int.MIN_VALUE: the loop is the loop-variable form (no copy), as
// kotlinc's `canOverflow` gives it.
fun reversedToMin(n: Int): Int {
    var t = 0
    for (i in (Int.MIN_VALUE..n).reversed()) {
        if (i < -2) break
        t += i
    }
    return t
}

fun reversedToMinConstant(): Int {
    var t = 0
    for (i in (Int.MIN_VALUE..5).reversed()) {
        if (i < 3) break
        t += i
    }
    return t
}

fun reversedDownToMin(k: Int) {
    for (i in (Int.MIN_VALUE downTo k).reversed()) print(i)
    println()
}

fun reversedStepToMin(n: Int): Int {
    var t = 0
    for (i in (Int.MIN_VALUE..n step 2).reversed()) {
        if (i < -3) break
        t += i
    }
    return t
}

fun main() {
    println(reversedToMin(3))
    println(reversedToMinConstant())
    reversedDownToMin(0)
    reversedDownToMin(Int.MIN_VALUE)
    println(reversedStepToMin(4))
}
