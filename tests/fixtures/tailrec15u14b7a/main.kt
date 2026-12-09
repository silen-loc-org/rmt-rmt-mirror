tailrec fun countDown(n: Int) {
    if (n > 0) countDown(n - 1)
}

tailrec fun printDown(n: Int) {
    println(n)
    if (n > 0) printDown(n - 1)
}

tailrec fun ifElse(n: Int) {
    if (n > 0) ifElse(n - 1) else println("end")
}

tailrec fun withReturn(n: Int) {
    if (n > 0) {
        withReturn(n - 1)
        return
    }
    println("r")
}

tailrec fun explicitReturn(n: Int) {
    if (n > 0) explicitReturn(n - 1)
    return
}

tailrec fun exprBody(n: Int): Unit = if (n > 0) exprBody(n - 1) else println("x")

tailrec fun onlyCall(n: Int) {
    if (n < 0) return
    onlyCall(n - 1)
}

tailrec fun whenUnit(n: Int) {
    when {
        n > 0 -> whenUnit(n - 1)
        else -> println("w")
    }
}

tailrec fun withPrint(n: Int, s: String) {
    println(s)
    if (n > 0) withPrint(n - 1, s + "!")
}

fun main() {
    countDown(3)
    printDown(2)
    ifElse(2)
    withReturn(2)
    explicitReturn(2)
    exprBody(2)
    onlyCall(2)
    whenUnit(2)
    withPrint(2, "a")
}
