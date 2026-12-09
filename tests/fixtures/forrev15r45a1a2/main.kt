// A reversed `step` progression: the counter starts at `getProgressionLastElement(a, b, c)`, then steps by -c.
fun reversedStep(n: Int): Int {
    var t = 0
    for (i in (0..n step 3).reversed()) t = t * 10 + i
    return t
}

fun reversedStepFrom(n: Int): Int {
    var t = 0
    for (i in (1..n step 2).reversed()) {
        if (i == 3) continue
        t += i
    }
    return t
}

fun reversedStepConstant() {
    for (i in (0..5 step 2).reversed()) print(i)
    println()
}

fun reversedStepLocal(k: Int, n: Int) {
    for (i in (k..n step 2).reversed()) {
        if (i == 0) break
        print(i)
    }
    println()
}

fun main() {
    println(reversedStep(10))
    println(reversedStep(0))
    println(reversedStepFrom(7))
    reversedStepConstant()
    reversedStepLocal(1, 9)
    reversedStepLocal(4, 3)
}
