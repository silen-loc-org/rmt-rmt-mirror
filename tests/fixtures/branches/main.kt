fun sign(n: Int) {
    if (n < 1) {
        println("low")
    } else {
        println("high")
    }
}

fun grade(n: Int): Int {
    if (n == 1) {
        return 10
    } else {
        return 20
    }
}

fun check(n: Int) {
    if (n != 3) {
        println(n)
    }
}

fun main() {
    sign(0)
    sign(4)
    println(grade(1))
    println(grade(2))
    check(3)
    check(5)
}
