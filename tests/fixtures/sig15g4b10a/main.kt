open class Open
class Final

fun a(f: (String) -> Int) {}
fun b(f: (Any) -> Int) {}
fun c(f: (Open) -> Int) {}
fun d(f: (Final) -> Int) {}
fun e(): (String) -> Int = { it.length }
fun g(): (Any) -> Int = { 1 }
fun h(): (Open) -> Int = { 1 }
fun k(f: (Int) -> Int) {}
