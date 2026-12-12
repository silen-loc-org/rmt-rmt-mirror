// A boxed `kotlin.Result` discarded as a statement (row 15u39c5d): `removeAt(0)` returns the element boxed and kotlinc pops
// the `Object`; `ident(r)` is a generic call whose value is discarded. Each element of the list is read back after the removal.
fun mk(s: String): Result<String> = Result.success(s)
fun mkF(s: String): Result<String> = Result.failure(IllegalStateException(s))
fun ident(r: Result<String>): Result<String> = r
fun main() {
    val r = mk("x")
    val f = mkF("bad")
    val ms = mutableListOf<Result<String>>()
    ms.add(r)
    ms.add(f)
    ms.removeAt(0)
    println(ms.size)
    println(ms[0].isFailure)
    ident(r)
    println(ident(f).isFailure)
}
