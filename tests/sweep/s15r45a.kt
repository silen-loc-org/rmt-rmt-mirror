// Progressions of row 15r45a: reversed bounds and steps, Int.MIN_VALUE, empty reversals, `step` of `downTo` and
// `until`, the line of the increment, `indices` of a CharSequence, and a wider `var` of a progression.
fun reversedCallLast(g: () -> Int, n: Int): Int {
    var t = 0
    for (i in (g()..n).reversed()) {
        if (i == 2) continue
        t += i
    }
    return t
}

fun reversedCallFirst(g: () -> Int, n: Int): Int {
    var t = 0
    for (i in (n downTo g()).reversed()) t += i
    return t
}

fun reversedStep(n: Int): Int {
    var t = 0
    for (i in (0..n step 3).reversed()) t = t * 10 + i
    return t
}

fun reversedStepLocal(k: Int, n: Int) {
    for (i in (k..n step 2).reversed()) {
        if (i == 0) break
        print(i)
    }
    println()
}

fun reversedToMin(n: Int): Int {
    var t = 0
    for (i in (Int.MIN_VALUE..n).reversed()) {
        if (i < -2) break
        t += i
    }
    return t
}

fun reversedDownToMin(k: Int) {
    for (i in (Int.MIN_VALUE downTo k).reversed()) print(i)
    println()
}

fun emptyReversed(): Int {
    var t = 0
    for (i in (0..-3).reversed()) t += i
    return t
}

fun downToStepLocal(n: Int, k: Int): Int {
    var t = 0
    for (i in n downTo k step 2) {
        if (i == 3) break
        t += i
    }
    return t
}

fun downToStepExpression(n: Int): Int {
    var t = 0
    for (i in n downTo n - 5 step 2) t += i
    return t
}

fun untilStep(n: Int): Int {
    var t = 0
    for (i in 0 until n step 3) t += i
    return t
}

fun untilStepParenthesized(n: Int): Int {
    var t = 0
    for (i in (0 until n) step 2) {
        if (i == 2) continue
        t += i
    }
    return t
}

fun sameLine(n: Int): Int {
    var t = 0
    for (i in 0..n) t += i
    return t
}

fun charSequenceIndices(cs: CharSequence): Int {
    var t = 0
    for (i in cs.indices) t += i
    return t
}

fun charSequenceReversed(cs: CharSequence) {
    for (i in cs.indices.reversed()) print(i)
    println()
}

fun varWidened(n: Int): Int {
    var r: IntProgression = 0..n
    var t = 0
    for (i in r) t += i
    return t
}

fun main() {
    println(reversedCallLast({ 1 }, 4))
    println(reversedCallFirst({ 1 }, 4))
    println(reversedStep(10))
    reversedStepLocal(1, 9)
    println(reversedToMin(3))
    reversedDownToMin(Int.MIN_VALUE)
    println(emptyReversed())
    println(downToStepLocal(9, 1))
    println(downToStepExpression(10))
    println(untilStep(10))
    println(untilStepParenthesized(7))
    println(sameLine(4))
    println(charSequenceIndices("abcd"))
    charSequenceReversed("xyz")
    println(varWidened(4))
}
