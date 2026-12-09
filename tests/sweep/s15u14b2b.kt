class Svc { lateinit var name: String; val big by lazy { println("init"); 42 } }
val lazyV: String by lazy { println("init"); "v" }
fun main() { val s = Svc(); s.name = "n"; println(s.name); println(s.big); println(s.big); println(lazyV) }
