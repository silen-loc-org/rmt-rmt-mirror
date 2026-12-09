// `step 1` of an `until`: the same stepped `IntProgression` temporary as `step 2` or `step 3`
// (row 15r45a4a). Probes `s1`, `s1b`, `s1c` (kotlinc output).
fun untilStepOne(n: Int): Int {
    var t = 0
    for (i in 0 until n step 1) t += i
    return t
}

fun untilStepOneFrom(n: Int) {
    for (i in 1 until n step 1) print(i)
    println()
}

fun untilStepOneContinue(n: Int) {
    for (i in 0 until n step 1) {
        if (i == 2) continue
        print(i)
    }
    println()
}

fun untilStepLarge(n: Int) {
    for (i in 0 until n step 40000) print(i)
    println()
}

fun main() {
    println(untilStepOne(5))
    untilStepOneFrom(4)
    untilStepOneContinue(4)
    untilStepLarge(100000)
}
