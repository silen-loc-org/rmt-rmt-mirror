package p

class Failure(val m: String)
class LF(val f: List<Failure>, val c: Exception? = null, val target: Any? = null) : Exception()

fun build(xs: List<String>, t: Any): LF = LF(xs.map { Failure(it) }, target = t)
