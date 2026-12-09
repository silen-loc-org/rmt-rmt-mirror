// A `step` of a `downTo` with a non-constant last: a local is read in place, another bound is stored in a temporary
// before the counter.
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

fun downToStepCall(n: Int, g: () -> Int): Int {
    var t = 0
    for (i in n downTo g() step 2) t = t * 3 + i
    return t
}

fun downToStepConstant(n: Int): Int {
    var t = 0
    for (i in n downTo 0 step 2) t += i
    return t
}

fun main() {
    println(downToStepLocal(9, 1))
    println(downToStepLocal(2, 5))
    println(downToStepExpression(10))
    println(downToStepCall(9, { 2 }))
    println(downToStepConstant(7))
}
