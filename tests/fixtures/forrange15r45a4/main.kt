// A `step` of an `until`: the stepped progression is an `IntProgression` temporary, read through getFirst,
// getLast and getStep.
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

fun untilStepFrom(n: Int) {
    for (i in 1 until n step 2) print(i)
    println()
}

fun untilStepExpression(n: Int) {
    for (i in 0 until n * 2 step 2) print(i)
    println()
}

fun main() {
    println(untilStep(10))
    println(untilStepParenthesized(7))
    untilStepFrom(8)
    untilStepExpression(3)
}
