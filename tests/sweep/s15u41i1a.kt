enum class St { X, Y, Z }
enum class One { A }

fun one(before: St): Int {
    val next: Int = when (before) {
        St.X -> 1
        else -> 2
    }
    return next
}

fun several(before: St): Int {
    val next: Int = when (before) {
        St.X, St.Y -> 1
        else -> 2
    }
    return next
}

fun statement(before: St) {
    when (before) {
        St.Z -> println("z")
        else -> println("other")
    }
}

fun exhaustiveOne(before: One): Int {
    val next: Int = when (before) {
        One.A -> 7
    }
    return next
}

fun main() {
    println(one(St.X))
    println(one(St.Y))
    println(several(St.Y))
    println(several(St.Z))
    statement(St.Z)
    statement(St.X)
    println(exhaustiveOne(One.A))
}
