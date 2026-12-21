// Sweep of row 15u22c6ba: with on a call, a property, a when, a String member or an if (fixture withcall15u22c6ba).
// A call, a property read, a `when`, a `String` member or an `if` as the argument of `with` (row 15u22c6ba): primitive
// results in statement, `val`, `return` and `println` positions, one line and several lines. Each shape is its own
// function, except `twoCalls`, `twoStmts`, `afterLocal` and `bodyLocal`, which put two inlined blocks in one method.
class Box(val n: Int)
class Counter {
    val n: Int get() = 4
}

fun f(): Int = 4
fun fc(): Char = 'q'
fun fb(): Boolean = true

fun callStmt() {
    with(f()) { println(this) }
}

fun callVal(): Int {
    val r = with(f()) { this + 1 }
    return r
}

fun callRetChar(): Char {
    return with(fc()) { this }
}

fun callStmtMulti() {
    with(f()) {
        println(this)
    }
}

fun callValMultiBool(): Boolean {
    val r = with(fb()) {
        this
    }
    return r
}

fun propStmt() {
    val b = Box(4)
    with(b.n) { println(this) }
}

fun propVal(): Int {
    val b = Box(4)
    val r = with(b.n) { this * 3 }
    return r
}

fun getterStmt() {
    val c = Counter()
    with(c.n) { println(this) }
}

fun whenStmt(x: Int) {
    with(when (x) { 1 -> 10; else -> 20 }) { println(this) }
}

fun whenValMulti(x: Int): Int {
    val r = with(when (x) { 1 -> 10; 2 -> 11; else -> 20 }) {
        this + 1
    }
    return r
}

fun whenRet(x: Int): Int {
    return with(when (x) { 1 -> 10; else -> 20 }) { this }
}

fun ifArg(x: Int): Int {
    val r = with(if (x > 0) 1 else 2) { this + 1 }
    return r
}

fun lengthStmt(s: String) {
    with(s.length) { println(this) }
}

fun indexVal(s: String): Int {
    val r = with(s.indexOf('l')) { this + 1 }
    return r
}

fun charRet(s: String): Char {
    return with(s[0]) { this }
}

fun boolVal(s: String): Boolean {
    val r = with(s.isEmpty()) { this }
    return r
}

fun boolStmt(s: String) {
    with(s.isEmpty()) { println(this) }
}

fun emptyBody() {
    with(f()) { }
}

fun bodyLocal() {
    with(f()) {
        val z = this * 2
        println(z)
    }
}

fun twoCalls(): Int {
    val r = with(f()) { this + 1 }
    val q = with(f()) { this * 2 }
    return r + q
}

fun twoStmts() {
    with(f()) { println(this) }
    with(f()) { println(this + 1) }
}

fun afterLocal() {
    val k = 3
    println(k)
    with(f()) { println(this) }
}

fun main() {
    callStmt()
    println(callVal())
    println(callRetChar())
    callStmtMulti()
    println(callValMultiBool())
    propStmt()
    println(propVal())
    getterStmt()
    whenStmt(1)
    println(whenValMulti(2))
    println(whenRet(3))
    println(ifArg(5))
    lengthStmt("hello")
    println(indexVal("hello"))
    println(charRet("xy"))
    println(boolVal("ab"))
    boolStmt("")
    emptyBody()
    bodyLocal()
    println(twoCalls())
    twoStmts()
    afterLocal()
    println(with(f()) { this + 1 })
}
