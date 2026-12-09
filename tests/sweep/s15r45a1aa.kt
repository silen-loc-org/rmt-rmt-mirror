// Row 15r45a1a: reversed progressions whose reversed last is not a constant (canOverflow true).
fun firstVariable(k: Int, n: Int) {
    for (i in (k..n).reversed()) {
        print(i)
        print(" ")
    }
    println("")
}

fun downToVariable(n: Int) {
    for (i in (n downTo 0).reversed()) {
        print(i)
        print(" ")
    }
    println("")
}

fun lastConstant(k: Int): Int {
    var sum = 0
    for (i in (k..5).reversed()) {
        if (i == 3) continue
        sum += i
    }
    return sum
}

fun bothVariable(n: Int, k: Int) {
    for (i in (n downTo k).reversed()) print(i)
    println("")
}

fun firstConstantDown(k: Int) {
    for (i in (5 downTo k).reversed()) print(i)
    println("")
}

fun main() {
    firstVariable(1, 3)
    firstVariable(4, 2)
    downToVariable(3)
    println(lastConstant(0))
    bothVariable(3, 1)
    firstConstantDown(2)
    firstConstantDown(7)
}
