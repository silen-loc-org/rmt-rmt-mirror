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

tailrec fun whenUnit(n: Int) {
    when {
        n > 0 -> whenUnit(n - 1)
        else -> println("w")
    }
}

fun main() {
    countDown(3)
    printDown(2)
    ifElse(2)
    withReturn(2)
    whenUnit(2)
    println("done")
}
