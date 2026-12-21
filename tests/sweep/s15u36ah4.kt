fun elvisVal(p: String?): String = p?.plus("a") ?: "none"

fun elvisVar(p: String?): String {
    var t = p
    t = t?.plus("a") ?: "d"
    return t
}

fun elvisStmt(p: String?) {
    p?.plus("a") ?: "none"
}

fun elvisStmtCall(p: String?) {
    p?.plus("a") ?: println("n")
}

fun varStmt(p: String?) {
    var t: String? = p
    t?.plus("a") ?: println("n")
    println(t)
}

fun elvisInit(p: String?): String {
    val r = p?.plus("a") ?: "none"
    return r
}

fun chainValue(p: String?): String? = p?.plus("a")?.uppercase()

fun chainElvis(p: String?): String = p?.plus("a")?.uppercase() ?: "none"

fun valChainElvis(p: String?): String = p?.plus("a")?.plus("b") ?: "none"

fun chainElvisOther(p: String?): String = p?.uppercase()?.plus("a") ?: "none"

fun main() {
    println(elvisVal("x"))
    println(elvisVal(null))
    println(elvisVar("x"))
    println(elvisVar(null))
    elvisStmt("x")
    elvisStmt(null)
    elvisStmtCall("x")
    elvisStmtCall(null)
    varStmt("x")
    varStmt(null)
    println(elvisInit("x"))
    println(elvisInit(null))
    println(chainValue("x"))
    println(chainValue(null))
    println(chainElvis("x"))
    println(chainElvis(null))
    println(valChainElvis("x"))
    println(valChainElvis(null))
    println(chainElvisOther("x"))
    println(chainElvisOther(null))
}
