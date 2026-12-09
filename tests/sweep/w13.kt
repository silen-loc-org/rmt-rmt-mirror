class Svc { lateinit var name: String; val big by lazy { println("init"); 42 } }
fun main() { val s = Svc(); s.name = "n"; println(s.name); println(s.big); println(s.big) }
