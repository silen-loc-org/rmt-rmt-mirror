fun reversedFirstVariable(k: Int, n: Int) {
    for (i in (k..n).reversed()) print(i)
}

fun reversedDownToVariable(n: Int) {
    for (i in (n downTo 0).reversed()) print(i)
}

fun reversedLastConstant(k: Int) {
    for (i in (k..5).reversed()) print(i)
}

fun reversedDownToBoth(n: Int, k: Int) {
    for (i in (n downTo k).reversed()) print(i)
}

fun reversedDownToFirstConstant(k: Int) {
    for (i in (5 downTo k).reversed()) print(i)
}

fun reversedBody(k: Int): Int {
    var total = 0
    for (i in (k..5).reversed()) {
        if (i == 3) continue
        if (i == 0) break
        total += i
    }
    return total
}

fun main() {
    reversedFirstVariable(1, 3)
    reversedFirstVariable(4, 2)
    reversedDownToVariable(3)
    reversedLastConstant(2)
    reversedDownToBoth(3, 1)
    reversedDownToFirstConstant(2)
    println(reversedBody(0))
}
