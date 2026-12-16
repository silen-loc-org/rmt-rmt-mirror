// The slot of a try/finally's catch-all exception inside an inlined lambda whose result is a `try` of type
// Nothing (`error` as the body): the body's unused value temporary is freed, so the finally's exception takes
// its slot. A statement `try` of the same shape keeps the temporary (its finally's exception is one slot later).

fun viaRun(): Int {
    val r: Int = run {
        try {
            error("inner")
        } finally {
            println("c")
        }
    }
    return r
}

fun statementTry() {
    try {
        try {
            error("inner")
        } finally {
            println("c")
        }
    } catch (e: Throwable) {
        println(e.message)
    }
}

fun main() {
    statementTry()
    println(viaRun())
}
