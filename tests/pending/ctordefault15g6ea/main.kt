package p

class Meta(val n: String)
class Missing(val m: Meta)
class LF(val f: List<Missing>, val c: Exception? = null, val target: Any? = null, val msg: String = "") : Exception()
class B(val metas: List<Meta>) {
  fun r(f: (Any) -> List<String>): (Any) -> String = { f(it).firstOrNull() ?: throw LF(metas.map(::Missing), target = it) }
}
