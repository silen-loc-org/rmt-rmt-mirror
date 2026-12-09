fun reversed(n: Int) {
    for (i in (0 until n).reversed()) print(i)
}

fun valueRange(n: Int) {
    val r = 0..n
    for (i in r) print(i)
}

fun reversedBody(n: Int) {
    val x = n + 1
    for (i in (0 until x).reversed()) {
        if (i == 1) continue
        if (i == 0) break
        print(i)
    }
}

fun nested(n: Int) {
    val x = 2
    val r = 0..n
    var total = 0
    for (i in r) {
        for (j in r) total += j
        if (i == 3) break
        total += i
    }
    print(total + x)
}

fun indicesOfString(s: String) {
    for (i in s.indices) print(i)
}

fun indicesOfLiteral() {
    for (i in "ab".indices) print(i)
}

fun downToStep(n: Int) {
    for (i in n downTo 0 step 2) print(i)
}

fun downToStepConstant() {
    for (i in 10 downTo 0 step 3) print(i)
}

fun rangeStepOne(n: Int) {
    for (i in 0..n step 1) print(i)
}

fun untilValue(n: Int) {
    val r = 0 until n
    val s = 2
    for (i in r) print(i + s)
}

fun rangeParameter(r: IntRange) {
    for (k in r) print(k)
}

fun sameLineAssign(n: Int) {
    var t = 0
    val r = 0..n
    for (i in r) t += i
    print(t)
}

fun main() {
    reversed(3)
    valueRange(2)
    reversedBody(3)
    nested(4)
    indicesOfString("xyz")
    indicesOfLiteral()
    downToStep(9)
    downToStepConstant()
    rangeStepOne(4)
    untilValue(2)
    rangeParameter(1..2)
    sameLineAssign(3)
}
