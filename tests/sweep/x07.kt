class InitOrder { val a = "a".also { println("init a") }; init { println("init block") }; val b = "b".also { println("init b") } }
fun main() { InitOrder(); println("done") }
