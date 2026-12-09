fun constantFirst() {
    for (i in 0..4 step 1) print(i)
}

fun variableFirst(n: Int) {
    for (i in n..4 step 1) print(i)
}

fun variableLast(n: Int) {
    for (i in 0..n step 1) print(i)
}

fun sumStepOne(): Int {
    var total = 0
    for (i in 1..3 step 1) total += i
    return total
}

fun bodyWithJumps(): Int {
    var total = 0
    for (i in 0..6 step 1) {
        if (i == 2) continue
        if (i == 5) break
        total += i
    }
    return total
}

fun main() {
    constantFirst()
    variableFirst(2)
    variableLast(3)
    println(sumStepOne())
    println(bodyWithJumps())
}
