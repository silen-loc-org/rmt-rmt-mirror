fun more(i: Int): Boolean = i < 4

fun flagLoop(): Int {
    var flag = true
    var n = 0
    do {
        n++
        if (n == 3) flag = false
    } while (flag)
    return n
}

fun nonBlock(): Int {
    var i = 0
    do i++ while (i < 3)
    return i
}

fun callCond(): Int {
    var i = 0
    do {
        i += 2
    } while (more(i))
    return i
}

fun nested(): Int {
    var total = 0
    outer@ for (a in 0 until 4) {
        var b = 0
        do {
            b++
            if (b == 2) continue
            if (a == 2) continue@outer
            total += a * b
        } while (b < 3)
    }
    return total
}

fun labeledBreak(): Int {
    var k = 0
    loop@ do {
        k++
        if (k > 5) break@loop
    } while (k < 100)
    return k
}

fun valCond(): Int {
    var i = 0
    do {
        val step = if (i < 2) 1 else 2
        i += step
    } while (i < 7 && step > 0)
    return i
}

fun main() {
    println(flagLoop())
    println(nonBlock())
    println(callCond())
    println(nested())
    println(labeledBreak())
    println(valCond())
}
