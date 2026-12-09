// Row 15r45a6a: `step 1` of a last-inclusive `..` with a constant last keeps the `..` header (if-guarded do-while).
fun constantFirst(): Int {
    var sum = 0
    for (i in 0..4 step 1) {
        print(i)
        sum += i
    }
    println("")
    return sum
}

fun fromParam(n: Int) {
    for (i in n..4 step 1) print(i)
    println("")
}

fun fromParamPast(n: Int) {
    for (i in n..4 step 1) print(i)
    println("|")
}

fun negatives() {
    for (i in -3..-1 step 1) print(i)
    println("")
}

fun withBreak(): Int {
    var t = 0
    for (i in 1..9 step 1) {
        if (i == 3) continue
        if (i == 7) break
        t += i
    }
    return t
}

fun main() {
    println(constantFirst())
    fromParam(2)
    fromParam(9)
    fromParamPast(4)
    negatives()
    println(withBreak())
}
