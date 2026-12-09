fun reversedInclusive(n: Int) {
    for (i in (0..n).reversed()) print(i)
}

fun reversedIndices(s: String) {
    for (i in s.indices.reversed()) print(s[i])
}

fun downToStepOne(n: Int) {
    for (i in n downTo 0 step 1) print(i)
}

fun reversedBody(n: Int): Int {
    var total = 0
    for (i in (0..n).reversed()) {
        if (i == 1) continue
        if (i == 0) break
        total += i
    }
    return total
}

fun reversedSameLine(n: Int) {
    var t = 0
    for (i in (0..n).reversed()) t += i
    print(t)
}

fun reversedFirstConstant(k: Int) {
    for (i in (2..k).reversed()) print(i)
}

fun reversedBothConstant() {
    for (i in (0..5).reversed()) print(i)
}

fun reversedArray(a: IntArray) {
    for (i in a.indices.reversed()) print(a[i])
}

fun reversedList(l: List<Int>) {
    for (i in l.indices.reversed()) print(l[i])
}

fun main() {
    reversedInclusive(3)
    reversedIndices("abc")
    downToStepOne(3)
    println(reversedBody(4))
    reversedSameLine(3)
    reversedFirstConstant(4)
    reversedBothConstant()
    reversedArray(intArrayOf(7, 8))
    reversedList(listOf(5, 6))
}
