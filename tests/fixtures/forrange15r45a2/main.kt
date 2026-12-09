fun steppedLocal(n: Int) {
    val r = 0..n step 3
    for (i in r) print(i)
}

fun downToLocal(n: Int) {
    val r = n downTo 0
    for (i in r) print(i)
}

fun declaredProgression(n: Int) {
    val r: IntProgression = 0..n
    for (i in r) print(i)
}

fun varStep(n: Int) {
    var r = 0..n step 3
    for (i in r) print(i)
}

fun varRange(n: Int) {
    var r = 0..n
    for (i in r) print(i)
}

fun reassigned(n: Int) {
    var r = 0..n
    for (i in r) {
        r = 5..6
        print(i)
    }
}

fun progressionParameter(r: IntProgression) {
    for (i in r) print(i)
}

fun longRangeParameter(r: LongRange) {
    for (i in r) print(i)
}

fun longRangeBody(n: Long): Long {
    val r = 0L..n
    var t = 0L
    for (i in r) {
        if (i == 2L) continue
        t += i
    }
    return t
}

fun charRangeBreak() {
    val r = 'a'..'e'
    for (c in r) {
        if (c == 'c') break
        print(c)
    }
}

fun charRangeLocal() {
    val r = 'x'..'z'
    for (c in r) print(c)
}

fun main() {
    steppedLocal(7)
    downToLocal(3)
    declaredProgression(2)
    varStep(7)
    varRange(2)
    reassigned(2)
    progressionParameter(0..4 step 2)
    longRangeParameter(1L..3L)
    println(longRangeBody(4L))
    charRangeBreak()
    charRangeLocal()
}
