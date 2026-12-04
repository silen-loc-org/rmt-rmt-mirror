package p

fun a(xs: List<String>) = xs.map { }
fun b(xs: List<String>) = xs.map { it }
fun c(xs: List<String>, f: (String) -> Unit) = xs.map { f(it) }
class Req(val q: Map<String, String?>) { fun query(n: String, v: String?) = Req(q + (n to v)) }
fun d(values: List<Unit?>, target: Req, name: String) = values.fold(target) { m, _ -> m.query(name, null) }
fun e(xs: List<String>) = xs.map { }.size
