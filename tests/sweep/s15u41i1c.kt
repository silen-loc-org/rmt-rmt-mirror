enum class St { X, Y, Z }

class Box(val s: St?)

fun nullOnly(before: St?): Int {
    return when (before) {
        null -> 1
        else -> 2
    }
}

fun nullOnlyStatement(before: St?) {
    when (before) {
        null -> println("null")
        else -> println("other")
    }
}

fun nullOnlyNamed(e: St?): Int {
    return when (val x = e) {
        null -> 4
        else -> 5
    }
}

fun nullOnlyProperty(b: Box): Int {
    return when (b.s) {
        null -> 6
        else -> 7
    }
}

fun nullOnlyCall(v: St?): Int {
    return when (v) {
        null -> 8
        else -> 9
    }
}

fun main() {
    println(nullOnly(null))
    println(nullOnly(St.X))
    println(nullOnly(St.Z))
    nullOnlyStatement(null)
    nullOnlyStatement(St.Y)
    println(nullOnlyNamed(null))
    println(nullOnlyNamed(St.X))
    println(nullOnlyProperty(Box(null)))
    println(nullOnlyProperty(Box(St.Z)))
    println(nullOnlyCall(null))
    println(nullOnlyCall(St.Y))
}
